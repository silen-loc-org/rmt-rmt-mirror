typealias Parameters = List<Pair<String, String?>>

fun Parameters.domain(): String? = find { it.first.equals("Domain", true) }?.second

fun Parameters.maxAge(): Long? = find { it.first.equals("Max-Age", true) }?.second?.toLongOrNull()

fun Parameters.secure(): Boolean = find { it.first.equals("secure", true) } != null

fun main() {
    val ps = listOf("Domain" to "x", "Max-Age" to "3")
    println(ps.domain())
    println(ps.maxAge())
    println(ps.secure())
}
