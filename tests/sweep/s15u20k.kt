// Inner classes: an annotated constructor parameter (row 15u20i), a secondary constructor (15u20f), an
// inner class that extends a class (15u20e), an inner class with type parameters (15u20c), and an inner
// class of an inner class (15u20d).
open class Base(val n: Int) {
    fun describe(): String = "base$n"
}

class Outer(val base: Int) {
    inner class In(val s: String, val n: Int) {
        fun show(): String = s + n + base
    }

    inner class Sec(val k: Int) {
        constructor() : this(9)
        constructor(a: String) : this(a.length)
        fun value(): Int = k + base
    }

    inner class Ext(val k: Int) : Base(3) {
        fun value(): Int = k + base + n
    }

    inner class Box<T>(val t: T) {
        fun get(): T = t
        fun twice(): String = "" + base + get()
    }

    inner class Mid(val k: Int) {
        inner class Deeper(val m: Int) {
            fun value(): Int = m + k + base
        }
    }
}

fun main() {
    val o = Outer(10)
    println(o.In("a", 2).show())
    println(o.Sec(3).value())
    println(o.Sec().value())
    println(o.Sec("abcd").value())
    println(o.Ext(4).value())
    println(o.Ext(1).describe())
    println(o.Box<String>("x").twice())
    println(o.Box(5).get())
    println(o.Mid(3).Deeper(4).value())
    println(counted())
}

// An inner class that increments a private property of its outer class (row 15u35l): the postfix and prefix
// forms, as a statement and as a value.
class Counter(private val base: Int) {
    private var calls = 0

    inner class Adder(private val step: Int) {
        fun apply(x: Int): Int {
            calls++
            ++calls
            val before = calls++
            return x + step + base + before
        }

        fun count(): Int = calls
    }
}

fun counted(): Int {
    val c = Counter(1)
    val a = c.Adder(2)
    a.apply(3)
    return a.count()
}
