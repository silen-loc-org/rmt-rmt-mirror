fun exact(): Boolean = "s" is String

fun sup(): Boolean = "s" is CharSequence

fun main() {
    println(exact())
    println(sup())
}
