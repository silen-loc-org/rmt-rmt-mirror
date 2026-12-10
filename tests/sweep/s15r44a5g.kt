// Increments through a value receiver (a call or a property read) of a companion's `var` (row 15r44a5g), a
// `@JvmField` companion `var` in prefix form from other code (row 15r44a5h), an increment that is the result of an
// inlined lambda on a property (row 15r44c8), and an increment of a shared `var` inside an anonymous object (row 15r44g3a).
fun make(): C.Companion = C.Companion

class C {
    companion object {
        var n = 0
        @JvmField
        var raw = 1
        fun inside(): Int {
            make().n++
            return ++make().n
        }
    }
    fun direct(): Int {
        make().n++
        make().raw++
        return --make().n
    }
}

class H {
    var c: C.Companion = C.Companion
    fun bump(): Int {
        this.c.n++
        return --this.c.n
    }
}

class Outer {
    companion object {
        @JvmField
        var raw = 4
        @JvmField
        var big = 1L
    }
}

class Other {
    fun go(): Int {
        val x = ++Outer.raw
        ++Outer.raw
        Outer.big = Outer.big + 3L
        val y = --Outer.raw + x
        return y + ++Outer.raw
    }
}

class Counter {
    var n = 5
    var big = 3L
    var d = 1.5
    var s: Short = 2
}

fun lambdaA(c: Counter) {
    c.run { n-- }
}

fun lambdaB(c: Counter): Int {
    return c.run { n++ }
}

fun lambdaC(c: Counter): Long {
    return c.run { big-- }
}

fun lambdaD(c: Counter): Double {
    return c.run { d++ }
}

fun lambdaE(c: Counter) {
    c.run { s++ }
}

interface S {
    fun go(): Int
}

fun counter(): S {
    var c = 0
    var big = 5L
    val o = object : S {
        override fun go(): Int {
            ++c
            c--
            val before = c++
            big++
            return ++c + before + (--c)
        }
    }
    return o
}

fun main() {
    C().direct()
    println(C.inside())
    println(make().n--)
    println(make().raw--)
    println(++make().raw)
    println(H().bump())
    make().n += 3
    println(C.n)
    println(Other().go())
    println(Outer.raw)
    val c = Counter()
    lambdaA(c)
    println(lambdaB(c))
    println(lambdaC(c))
    println(lambdaD(c))
    lambdaE(c)
    println(c.n)
    println(c.big)
    println(counter().go())
}
