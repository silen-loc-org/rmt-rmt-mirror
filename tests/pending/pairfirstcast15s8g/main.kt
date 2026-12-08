fun expiresOf(params: List<Pair<String, String?>>): String? =
    params.firstOrNull { it.first.equals("Expires", true) }?.second

fun keyLength(params: List<Pair<String, String?>>): Int =
    params.count { it.first.length > 2 }

fun keyAsAny(params: List<Pair<String, String?>>): Any? =
    params.firstOrNull { it.first == "x" }?.first

fun main() {
    println(expiresOf(listOf("expires" to "now", "a" to null)))
    println(keyLength(listOf("abc" to "x")))
    println(keyAsAny(listOf("x" to null)))
}
