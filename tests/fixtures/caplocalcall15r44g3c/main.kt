interface S {
    fun go(): Int
}

fun make(): S {
    var c = 1
    fun inc() { c += 2 }
    val o = object : S {
        override fun go(): Int {
            inc()
            return c
        }
    }
    return o
}

fun makeArg(): S {
    var c = 1
    fun inc(d: Int) { c += d }
    val o = object : S {
        override fun go(): Int {
            inc(3)
            return c
        }
    }
    return o
}

fun makeText(): S {
    var s = "a"
    fun add(x: Int) { s = s + x }
    val o = object : S {
        override fun go(): Int {
            add(7)
            return s.length
        }
    }
    return o
}

fun makeParam(p: Int): S {
    var c = 10
    fun bump(): Int { c += p; return c }
    val o = object : S {
        override fun go(): Int {
            val run = { bump() }
            return run() + bump()
        }
    }
    return o
}

fun main() {
    println(make().go())
    println(makeArg().go())
    println(makeText().go())
    println(makeParam(4).go())
}
