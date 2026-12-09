// A `val` of a nullable `Int` initialized with an `Int` literal is not null: `!!` has no check, and the local is an `int`
// unless an `Object` use boxes it (`println(k)`). Row 15u36ag.
fun ag1() { val k: Int? = 42; println(k!! + 1) }
fun ag2(): Int { val k: Int? = 42; return k!! + 1 }
fun ag3() { val k: Int? = 42; println(k) }
fun ag4(p: Int?) { val k: Int? = p; println(k!! + 1) }
fun ag5() { val k: Int? = 42; val m = k!! * 2; println(m) }
fun ag6() { val k: Int? = 42; println(k!!) }
fun ag8() { val k: Int? = 42; println(k!! + k!!) }
fun ag9() { val k: Int? = 42; println(k?.plus(1) ?: 0) }
fun ag10(): Int? { val k: Int? = 42; return k }

fun main() {
    ag1()
    println(ag2())
    ag3()
    ag4(3)
    ag5()
    ag6()
    ag8()
    ag9()
    println(ag10())
}
