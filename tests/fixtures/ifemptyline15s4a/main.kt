class U(val host: String, val path: String)

fun retrieve(uri: U): String {
    val requestHost = uri.host.lowercase()
    val requestPath = uri.path.ifEmpty { "/" }
    return requestHost + requestPath
}

fun main() {
    println(retrieve(U("A", "")))
}
