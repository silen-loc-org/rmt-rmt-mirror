fun viaLet(text: String): String {
    val (whole, frac) = text.split('.').let { it[0] to it.getOrElse(1) { "0" } }
    return whole + frac
}

fun main() {
    println(viaLet("1.2"))
}
