export type Style = {
    stroke?: string;
    fill?: string;
    width?: number;
    radius?: number;
};
export interface Hit {
    layer: string;
    index: number;
    id: string | number | null;
    type: 'Point' | 'LineString' | 'Polygon' | 'MultiPoint' | 'MultiLineString' | 'MultiPolygon';
    properties: Record<string, unknown> | null;
}
/** Page metadata from EonLociDB Maps. Count covers only the imported page. */
export interface MapsInfo {
    srid: 4326;
    version_id: string;
    truncated: boolean;
    count: number;
}
export interface TileOptions {
    maxEntries?: number;
    maxBytes?: number;
    concurrency?: number;
    retries?: number;
    timeoutMs?: number;
}
export interface TileStats {
    started: number;
    retries: number;
    cancelled: number;
    evicted: number;
    stale: number;
    ready: number;
    bytes: number;
    active: number;
    queued: number;
    failed: number;
}
export interface Options {
    /** Abort while mounting, or dispose the active map on host teardown. */
    signal?: AbortSignal;
    blank?: boolean;
    onPick?: (feature: Hit | null) => void;
    center?: [longitude: number, latitude: number];
    zoom?: number;
    xyz?: string;
    tileOptions?: TileOptions;
    onView?: (longitude: number, latitude: number, zoom: number) => void;
    onError?: (url: string) => void;
}
export interface MapView {
    /** Queue a layout check. ResizeObserver also tracks changes automatically. */
    resize(): void;
    reset(): void;
    setXYZ(template: string | null): void;
    refreshXYZ(): void;
    tileStats(): TileStats;
    /** x and y are CSS pixel offsets from the viewport center. */
    zoom(delta: number, x?: number, y?: number): void;
    setRoute(visible: boolean): void;
    addGeoJSON(name: string, data: string | object, style?: Style): void;
    /** Pass the original GeoJSON text and the SRID verified from the query. */
    addMaps(name: string, text: string, srid: 4326, style?: Style): MapsInfo;
    /** Null for plain GeoJSON. Throws for an unknown layer. */
    mapsInfo(name: string): MapsInfo | null;
    listLayers(): Array<{
        name: string;
        visible: boolean;
        count: number;
    }>;
    setVisible(name: string, visible: boolean): void;
    setStyle(name: string, style: Style): void;
    moveLayer(name: string, index: number): void;
    removeLayer(name: string): void;
    fitLayer(name: string): void;
    setBlank(value: boolean): void;
    /** x and y are CSS pixels from the content box’s top left. */
    pick(x: number, y: number): Hit | null;
    destroy(): void;
}
/** Mount a single map per canvas. An AbortSignal can cancel setup or release a live map. */
export declare function createMap(canvas: HTMLCanvasElement, bytes: ArrayBuffer | Uint8Array, options?: Options): Promise<MapView>;
