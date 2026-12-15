import java.util.function.Function
import java.util.function.Predicate

fun main() {
    val p = Predicate<Int> { val y: Int = it; y == 3 }
    val q = Predicate<Int> { val z: Int = it + 1; z > 4 }
    val f = Function<Int, String> { val n: Int = it; "n=" + n }
    println(p.test(3))
    println(p.test(4))
    println(q.test(4))
    println(f.apply(7))
}
