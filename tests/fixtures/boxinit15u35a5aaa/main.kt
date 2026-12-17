val plain: Any? = 5
val plain2: Any = 5
val num: Number = 5
val cmp: Comparable<Int> = 5
val ch: Any? = 'c'
val d: Any = 2.5
val b: Any = true
val zero: Any? = 0
val nullableInt: Int? = 5
private val hidden: Any = 5
var mutable: Any? = 4L

class C {
    val a: Any? = 5
    val b: Any = 2.5
    val c: Number = 7L
    val z: Any? = 0

    companion object {
        val k: Any = 3
        val kn: Number = 2.5f
    }
}

object O {
    val a: Any? = 5
    val b: Any = true
    val off: Any = false
    var c: Any? = 'x'
}

fun main() {
    println(plain)
    println(plain2)
    println(num)
    println(cmp)
    println(ch)
    println(d)
    println(b)
    println(zero)
    println(nullableInt)
    println(hidden)
    println(mutable)
    println(C().a)
    println(C.k)
    println(O.a)
    println(O.c)
}
