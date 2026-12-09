fun String?.orDash() = this ?: "-"
fun main() { val a: String? = null; println(a.orDash()); println("x".orDash()) }
