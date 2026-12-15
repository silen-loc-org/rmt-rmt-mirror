import java.util.function.Predicate

fun foo(i: Int) {
    println(i)
}

fun main() {
    val p = Predicate<Int> { val y = it; foo(y); y > 2 }
    println(p.test(3))
    println(p.test(1))
    val q = Predicate<Int> { val y = it; println(y); val z = y; println(z); z == 2 }
    println(q.test(2))
}
