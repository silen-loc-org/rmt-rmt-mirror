class R(val h: String?) {
    fun header(n: String): String? = h
}

fun R.directive(directive: String) =
    header("Cache-Control")?.let { Regex("$directive=(\\d+)").find(it) }?.groupValues?.lastOrNull()?.toLongOrNull()

fun main() {
    println(R("max-age=10").directive("max-age"))
    println(R(null).directive("max-age"))
}
