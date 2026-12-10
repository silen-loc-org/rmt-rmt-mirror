fun main() {
    val p = java.util.function.Predicate<Int> { it > 1 }
    println(p.test(2))
}
