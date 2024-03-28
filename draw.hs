#!/usr/bin/env nix-shell
#! nix-shell -p "haskellPackages.ghcWithPackages (p: with p; [Chart Chart-cairo])" -i runghc

import Graphics.Rendering.Chart.Easy
import Control.Monad (forM_)
import Graphics.Rendering.Chart.Backend.Cairo (toFile, fo_size)
import System.Directory (listDirectory)

main = do
    measurements <- drop 1 <$> readCsv "network-size.csv" -- drop csv header
    let fopts = def & fo_size .~ (800, 800)
    toFile fopts "coordinator-measurements.png" $ do
        layout_all_font_styles . font_size .= 14
        layout_title .= "Measurements by coordinator (avg)"
        layout_x_axis . laxis_title .= "parties in signing (amount)"
        layout_y_axis . laxis_title .= "transfer size (bytes)"

        let incoming = [(read t :: Int, read sent :: Int) | [t, sent, _] <- measurements]
        plot $ line "outgoing (from coordinator)" [incoming]
        let outgoing = [(read t :: Int, read recv :: Int) | [t, _, recv] <- measurements]
        plot $ line "incoming (to coordinator)" [outgoing]

readCsv :: FilePath -> IO [[String]]
readCsv path = map (splitBy ',') . lines <$> readFile path
    where
        splitBy _ [] = []
        splitBy char xs =
            let (i, t) = span (/= char) xs
            in i : splitBy char (drop 1 t)
