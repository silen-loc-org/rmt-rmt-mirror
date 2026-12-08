open class PathLens<T>(val name: String, val make: () -> T) {
    fun get(): T = make()
}

fun fixed(meta: String): PathLens<String> = object : PathLens<String>(meta, { meta + "!" }) {}

fun main() {
    println(fixed("m").get())
}
