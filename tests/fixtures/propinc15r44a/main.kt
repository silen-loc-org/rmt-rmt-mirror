class Counter {
    var n = 0

    fun bump() {
        this.n++
        n++
        ++n
        --this.n
    }

    fun value(): Int {
        val a = n++
        val b = ++n
        println(n++)
        println(++this.n)
        return a + b
    }
}

class Box(var n: Int)

class Big {
    var n = 0L
}

class Small {
    var s: Short = 1
    var c: Char = 'a'
    var d = 1.5
    var f = 2.5f
}

open class Base {
    open var n = 0

    fun bump() {
        n++
    }
}

class Derived : Base() {
    fun again() {
        this.n++
        println(n++)
    }
}

object Shared {
    var n = 0
}

class Lam {
    private var n = 0

    fun run(): Int {
        val f = { n++; 7 }
        f()
        return n
    }

    fun direct(): Int {
        n++
        return n
    }
}

var total = 0

class Other {
    fun add() {
        total++
        println(total++)
    }
}

fun bump() {
    total++
    val y = ++total
    println(y)
}

fun useBox(o: Box) {
    o.n++
    println(o.n++)
    val y = ++o.n
    println(y)
}

fun main() {
    val c = Counter()
    c.bump()
    println(c.value())
    useBox(Box(1))
    val big = Big()
    big.n++
    println(big.n++)
    val y = ++big.n
    println(y)
    val small = Small()
    small.s++
    println(small.s++)
    println(++small.s)
    small.c++
    println(small.c++)
    small.d++
    small.f--
    println(small.d)
    println(small.f)
    val base = Derived()
    base.bump()
    base.again()
    Shared.n++
    println(Shared.n++)
    println(++Shared.n)
    val l = Lam()
    println(l.run())
    println(l.direct())
    bump()
    Other().add()
    println(total)
}
