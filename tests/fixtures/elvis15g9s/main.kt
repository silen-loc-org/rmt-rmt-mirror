class Response(val status: Int)

class Store<T>(val name: String) {
    fun <R : Any?> optional(default: R): R = default
    fun <R> required(default: R): R = default
}

class Loader(val base: String) {
    private fun loadPath(path: String): Response? = if (path.startsWith(base)) Response(200) else null

    private fun withIndex(path: String) = "$path/index.html"

    fun load(path: String): Response =
        loadPath(path)
            ?: loadPath(withIndex(path))
            ?: Response(404)
}

fun main() {
    println(Loader("/a").load("/b").status)
    println(Store<Int>("x").optional("y") + Store<Int>("x").required("z"))
}
