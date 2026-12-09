fun ai(n: Int) = Integer.valueOf(n)

fun str(n: Int): String? {
    val x = ai(n)
    return x?.toString()
}

fun nul(): String? {
    val x = Integer.getInteger("rmt.no.such.property")
    return x?.toString()
}

fun main() {
    println(str(4))
    println(nul())
}
