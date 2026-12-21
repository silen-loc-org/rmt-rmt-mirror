// Sweep of row 15u20j1e1: an extension property whose receiver is an inner class of a generic class's type
// (`Outer<String>.In`): a top-level `val` and `var` with a setter, a member `val` and `var` with a setter, a
// generic `T` receiver, and a nullable receiver.
class Outer<U>(val u: U) {
    inner class In(var n: Int)
}

val Outer<String>.In.doubled: Int get() = n * 2

var Outer<String>.In.bumped: Int
    get() = n
    set(v) {
        n = v + 1
    }

val <T> Outer<T>.In.count: Int get() = n + 1

val Outer<String>.In?.orZero: Int get() = this?.n ?: 0

class Host {
    val Outer<String>.In.tripled: Int get() = n * 3

    var Outer<String>.In.shifted: Int
        get() = n
        set(v) {
            n = v - 1
        }

    fun run(o: Outer<String>): Int {
        val i = o.In(4)
        i.shifted = 9
        return i.tripled + i.shifted
    }
}

fun main() {
    val o = Outer("a")
    val i = o.In(3)
    println(i.doubled)
    i.bumped = 5
    println(i.bumped)
    println(o.In(6).count)
    val n: Outer<String>.In? = null
    println(n.orZero)
    println(o.In(7).orZero)
    println(Host().run(o))
}
