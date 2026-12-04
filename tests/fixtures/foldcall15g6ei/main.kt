package p

class R(val h: Map<String, String>) {
    fun header(n: String): String? = h[n]
    fun headerIfPresent(n: String, v: String?): R = this
}
private val SAFE = listOf("a", "b")

fun R.safe(src: R): R = SAFE.fold(this) { response, headerName ->
    response.headerIfPresent(
        headerName,
        src.header(headerName)
    )
}
