import java.util.function.Predicate

fun main() {
    val p = Predicate<Int> { val y: Int = it; y == 3 }
    println(p.test(3))
    println(p.test(4))
}
