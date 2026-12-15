# @f-one/tomography

Check a codebase against a map of the architecture it should have.

```
npm install -D @f-one/tomography
npx tomography init      # draft tomography.yaml from the code as it is
npx tomography check     # list where the code and the map differ
npx tomography serve     # look at the board
```

This package holds no code of its own: it runs the `tomography` command built for your platform,
which npm installs beside it. The documentation is at https://github.com/F-ONE-Group/tomography.

Tomography is built by [F-One](https://f-one.group).
