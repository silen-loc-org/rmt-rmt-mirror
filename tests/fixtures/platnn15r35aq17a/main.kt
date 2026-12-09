fun f1(p: String): Int = Integer.getInteger(p)!! + 1

fun f2(p: String): Int {
    val x = Integer.getInteger(p)
    return x!! + 1
}

fun main() {
    System.setProperty("n15r35aq17a", "41")
    println(f1("n15r35aq17a"))
    println(f2("n15r35aq17a"))
}
