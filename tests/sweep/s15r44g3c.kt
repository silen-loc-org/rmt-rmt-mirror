// A local function that takes a shared `var` (row 15r44g3c): called from a member of an anonymous object, from a
// lambda in that member, with an argument, and from a member of a class (the owner is the class, not the facade).
interface S {
    fun go(): Int
}

class Holder {
    fun make(): S {
        var c = 1
        fun inc() { c += 2 }
        val o = object : S {
            override fun go(): Int = run { inc(); c }
        }
        return o
    }
}

fun plain(): S {
    var c = 5
    fun inc(d: Int) { c -= d }
    val o = object : S {
        override fun go(): Int {
            val f = { inc(2) }
            f()
            inc(1)
            return c
        }
    }
    return o
}

fun text(): S {
    var s = "x"
    fun add(n: Int) { s = s + n }
    val o = object : S {
        override fun go(): Int {
            add(4)
            add(5)
            return s.length
        }
    }
    return o
}

fun main() {
    println(Holder().make().go())
    println(plain().go())
    println(text().go())
}
