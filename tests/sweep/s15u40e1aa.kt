import java.util.function.Predicate

fun main() {
    val p = Predicate<Int> { val y = it; println(y + 1); y > 2 }
    println(p.test(3))
    println(p.test(1))
    val q = Predicate<Int> { val y = it; println(y * 2); true }
    println(q.test(5))
}
