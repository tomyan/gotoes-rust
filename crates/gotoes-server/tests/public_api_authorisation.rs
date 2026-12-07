//! Uses the authorisation, the observer and the write timeout as an
//! application does: only through the crate's public items.

use std::convert::Infallible;
use std::future::ready;
use std::sync::{Arc, Mutex};

use axum::serve::Listener;
use gotoes::{Filter, Origin, Owners};
use gotoes_authorise::{
    NoFilterMap, ReadGrant, ReadScope, WriteGrant, origin_fn, read_scope_fn, write_scope_fn,
};
use gotoes_memorystore::MemoryStore;
use gotoes_server::{
    CallerFn, CallerResolver, Observation, Server, WriteTimeoutIo, WriteTimeoutListener, caller_fn,
};
use http::request::Parts;
use tokio::net::{TcpListener, TcpStream};

/// The carrier named by the request's bearer token, as a closure.
fn bearer()
-> CallerFn<impl Fn(&Parts) -> std::future::Ready<Result<String, std::fmt::Error>> + Copy> {
    caller_fn(|request: &Parts| {
        let header = request.headers.get(http::header::AUTHORIZATION);
        let carrier = header
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(str::to_owned);
        ready(carrier.ok_or(std::fmt::Error))
    })
}

#[tokio::test]
async fn given_only_public_items_then_a_closure_resolves_the_caller()
-> Result<(), Box<dyn std::error::Error>> {
    let resolver = bearer();
    let copied = resolver;
    assert_eq!(format!("{copied:?}"), "CallerFn");
    let mut request = http::Request::get("/v1/health")
        .header("authorization", "Bearer north")
        .body(())?
        .into_parts()
        .0;
    assert_eq!(resolver.resolve_caller(&request).await?, "north");
    request.headers.clear();
    assert!(resolver.resolve_caller(&request).await.is_err());
    Ok(())
}

#[tokio::test]
async fn given_only_public_items_then_a_server_is_authorised_observed_and_served_with_a_write_timeout()
-> Result<(), Box<dyn std::error::Error>> {
    let observed: Arc<Mutex<Vec<Observation>>> = Arc::default();
    let seen = Arc::clone(&observed);
    let server = Server::new(Arc::new(MemoryStore::new()))
        .with_authorisation(
            bearer(),
            read_scope_fn(|carrier: &String| {
                let owners = Owners::Only(vec![carrier.clone()]);
                let grant = ReadGrant::try_from(vec![Filter::default().with_owners(owners)]);
                ready(
                    grant
                        .map(ReadScope::<NoFilterMap>::new)
                        .map_err(gotoes_authorise::Error::from),
                )
            }),
            write_scope_fn(|carrier: &String, _| ready(WriteGrant::new(carrier.clone()))),
            origin_fn(|carrier: &String| ready(Ok::<_, Infallible>(Origin::new(carrier.clone())))),
        )
        .with_observer(move |_: &Parts, observation| {
            seen.lock().expect("not poisoned").push(observation);
        });
    let debug = format!("{server:?}");
    assert!(
        debug.contains("authorised: true") && debug.contains("observed: true"),
        "{debug}"
    );

    let bound = TcpListener::bind("127.0.0.1:0").await?;
    let address = bound.local_addr()?;
    let mut listener: WriteTimeoutListener<TcpListener> = server.write_timeout_listener(bound);
    assert_eq!(listener.local_addr()?, address);
    assert!(format!("{listener:?}").contains("WriteTimeoutListener"));
    let client = TcpStream::connect(address).await?;
    let (io, _): (WriteTimeoutIo<TcpStream>, _) = listener.accept().await;
    assert_eq!(io.get_ref().peer_addr()?, client.local_addr()?);
    assert!(format!("{io:?}").contains("WriteTimeoutIo"));
    let _router: axum::Router = server.into_router();
    assert!(observed.lock().expect("not poisoned").is_empty());
    Ok(())
}
