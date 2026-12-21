import kotlin.properties.Delegates

class Holder {
    var n: Long by Delegates.notNull()
    val s: String by Delegates.notNull()
    private var pv: Int by Delegates.notNull()

    fun use(): Long {
        n = 4L
        pv = 2
        return n + pv
    }
}

open class Base {
    open var k: Int by Delegates.notNull()
}

class Sub : Base()

object Singleton {
    var v: Long by Delegates.notNull()
}

class Outer {
    companion object {
        var c: Long by Delegates.notNull()
        private val cs: String by Delegates.notNull()
        fun cs(): String = cs
    }
}

fun main() {
    val h = Holder()
    try {
        println(h.n)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    h.n = 5L
    println(h.n)
    try {
        println(h.s)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    println(h.use())
    val b = Base()
    b.k = 4
    println(b.k)
    println(Sub().also { it.k = 3 }.k)
    Singleton.v = 6L
    println(Singleton.v)
    Outer.c = 8L
    println(Outer.c)
    try {
        println(Outer.cs())
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
}
