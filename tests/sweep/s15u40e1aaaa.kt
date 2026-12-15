import java.util.function.Predicate

fun main() {
    val a = Predicate<Int> { val y = it; val z = y; println(z); z == 2 }
    val b = Predicate<Int> { val y = it; println(y); val z = y; z == 2 }
    val c = Predicate<Int> { val y = it; println(y); val z = y; println(z); println(z); z == 2 }
    val d = Predicate<Int> { val y = it; println(y); val z = y; val w = z; println(w); w == 2 }
    println(a.test(2))
    println(a.test(3))
    println(b.test(2))
    println(b.test(3))
    println(c.test(2))
    println(c.test(5))
    println(d.test(2))
    println(d.test(4))
}
