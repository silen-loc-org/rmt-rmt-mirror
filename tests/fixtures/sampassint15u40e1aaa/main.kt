import java.util.function.Predicate

fun foo(i: Int) {
    println(i)
}

fun main() {
    val p = Predicate<Int> { val y = it; foo(y); true }
    println(p.test(3))
    val q = Predicate<Int> { val y = it; println(y); true }
    println(q.test(4))
    val r = Predicate<Int> { val y = it; val b = y == 3; val z = y; println(b); println(z); true }
    println(r.test(3))
}
