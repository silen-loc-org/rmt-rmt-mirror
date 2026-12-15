import java.util.function.Predicate

fun main() {
    val p = Predicate<Int> { val y = it; println(y + 1); true }
    println(p.test(3))
    println(p.test(4))
}
