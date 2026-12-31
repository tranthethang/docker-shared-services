# Publish and install npm packages with local Verdaccio

Goal: publish a test package locally, then install it in another project.

Before you start:

- Start Caddy from `docker-shared-services-proxy`.
- Run `make build` and `make setup` in the project root.
- Install Node.js and npm.

The default address is `https://verdaccio.sandbox.localhost/`. If you changed `DOMAIN` or `VERDACCIO_HOSTNAME`, use your address in every command.

## Start the registry and sign in

1. Start Verdaccio from the project root:

   ```bash
   cli/target/release/dss up --service verdaccio
   ```

2. Let Node.js trust your local certificate. You only do this once:

   ```bash
   echo 'export NODE_USE_SYSTEM_CA=1' >> ~/.zshrc
   ```

3. Load the setting in your current terminal:

   ```bash
   source ~/.zshrc
   ```

4. Check that the registry answers with `PONG`:

   ```bash
   npm ping --registry=https://verdaccio.sandbox.localhost/
   ```

5. Open `verdaccio/.env` and find your account. `VERDACCIO_USER` defaults to `admin`. The password is in `VERDACCIO_PASSWORD`.

6. Sign in with your account:

   ```bash
   npm login --registry=https://verdaccio.sandbox.localhost/ --auth-type=legacy
   ```

7. Check that npm shows your username:

   ```bash
   npm whoami --registry=https://verdaccio.sandbox.localhost/
   ```

You cannot register new accounts. Each container start rewrites the account file from `.env`. To change the password, edit `.env`, then repeat step 1.

## Publish a test package

1. Create an empty folder and open it:

   ```bash
   mkdir -p /tmp/demo-pkg && cd /tmp/demo-pkg
   ```

2. Create a package in the `@local` scope:

   ```bash
   npm init -y --scope=@local
   ```

3. Add a source file:

   ```bash
   echo "module.exports = () => 'hello from verdaccio'" > index.js
   ```

4. Add this entry to `package.json`, so `npm publish` targets your local registry:

   ```json
   "publishConfig": { "registry": "https://verdaccio.sandbox.localhost/" }
   ```

5. Publish the package:

   ```bash
   npm publish
   ```

## Install the package in another project

1. Create a second project:

   ```bash
   mkdir -p /tmp/demo-app && cd /tmp/demo-app && npm init -y
   ```

2. Point this project to Verdaccio:

   ```bash
   echo "registry=https://verdaccio.sandbox.localhost/" > .npmrc
   ```

3. Install the package:

   ```bash
   npm install @local/demo-pkg
   ```

4. Run it. You will see `hello from verdaccio`.

   ```bash
   node -e "console.log(require('@local/demo-pkg')())"
   ```

## Publish a new version

1. Go back to the package folder:

   ```bash
   cd /tmp/demo-pkg
   ```

2. Raise the version, because you cannot publish the same version twice:

   ```bash
   npm version patch
   ```

3. Publish again:

   ```bash
   npm publish
   ```

## Remove the test package

1. This deletes every published version and cannot be undone. In `/tmp/demo-pkg`, run:

   ```bash
   npm unpublish @local/demo-pkg --force
   ```

## Use Verdaccio for all projects

1. Change the default registry for your user:

   ```bash
   npm config set registry https://verdaccio.sandbox.localhost/
   ```

2. To go back to the public npm registry, run:

   ```bash
   npm config delete registry
   ```

## Keep a private scope off the public registry

By default, Verdaccio also looks up `@local` packages on the public npm registry. A public package with the same name could mix into yours.

1. Open `verdaccio/bin/render-config.mjs`.

2. Add this block just before the line `packages['@*/*'] = {`:

   ```js
   packages['@local/*'] = {
     access: '$all',
     publish: '$authenticated',
     unpublish: '$authenticated',
   };
   ```

3. Restart the container. If you set `SANDBOX_NAME`, the name is `<SANDBOX_NAME>-verdaccio`.

   ```bash
   docker restart verdaccio
   ```

## If something goes wrong

### You see `UNABLE_TO_VERIFY_LEAF_SIGNATURE`

Node.js does not trust your local certificate. Repeat steps 2 and 3 of [sign-in](#start-the-registry-and-sign-in). If the error stays, run `mkcert -install` once.

### You see `E401` or `ENEEDAUTH`

You are not signed in to this registry. Repeat the sign-in steps.

### You see `cannot publish over the previously published versions`

That version already exists. [Publish a new version](#publish-a-new-version).

### Yarn 1 still downloads from the old registry

An existing `yarn.lock` keeps the old download addresses. Delete the affected entries from `yarn.lock`, then run `yarn install`.

### A Docker build cannot reach the address

`*.sandbox.localhost` does not point to your computer from inside a container. For a container on the `backend_net` network, try `http://verdaccio:4873/`.
