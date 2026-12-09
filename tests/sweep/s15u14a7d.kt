fun exact(): Boolean = "s" is String
fun not(): Boolean = "s" !is String
fun nullable(): Boolean = "s" is String?
fun sup(): Boolean = "s" is CharSequence
fun any(): Boolean = "s" is Any
fun pick(): String = if ("s" is String) "yes" else "no"
fun main() {
    println(exact())
    println(not())
    println(nullable())
    println(sup())
    println(any())
    println(pick())
}
