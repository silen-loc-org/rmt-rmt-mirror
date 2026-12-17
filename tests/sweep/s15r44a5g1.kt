// Increments and compound stores through a value receiver of a companion `var` in shapes not measured before
// (row 15r44a5g1): a `private set` var in its companion (postfix, prefix, compound, a used value, the outer class's
// own code), a `private` companion var read through its accessors, a `@JvmField` var of a companion, and the
// companion of an interface.
fun make(): C.Companion = C.Companion
fun makeD(): D.Companion = D.Companion
fun makeJ(): J.Companion = J.Companion
fun makeI(): I.Companion = I.Companion

class C {
    companion object {
        var n = 0
            private set
        fun inside(): Int {
            make().n++
            return ++make().n
        }
        fun more(): Int {
            make().n += 2
            val v = make().n++
            return v + make().n
        }
        fun st() {
            ++make().n
        }
        fun st2() {
            --make().n
        }
        fun pst() {
            make().n--
        }
        fun pval(): Int {
            return make().n--
        }
    }
    fun viaOuter(): Int {
        make().n++
        return ++make().n
    }
}

class D {
    companion object {
        private var n = 0
        fun f(): Int {
            makeD().n++
            return ++makeD().n
        }
    }
}

class J {
    companion object {
        @JvmField
        var raw = 1
        fun f(): Int {
            makeJ().raw++
            val v = makeJ().raw++
            makeJ().raw += 2
            return ++makeJ().raw + v
        }
    }
    fun own(): Int {
        makeJ().raw += 2
        makeJ().raw = 3
        return raw
    }
}

interface I {
    companion object {
        var n = 0
        fun inside(): Int {
            makeI().n++
            return ++makeI().n
        }
    }
}

class Other {
    fun go() {
        makeJ().raw = 7
        makeJ().raw -= 1
        makeJ().raw += 2
        println(J.raw)
    }
}

fun main() {
    println(C.inside())
    println(C.more())
    C.st()
    C.st2()
    C.pst()
    println(C.pval())
    println(C().viaOuter())
    println(C.n)
    println(D.f())
    println(J.f())
    println(J().own())
    Other().go()
    I.n++
    makeI().n++
    println(++makeI().n)
    val v = makeI().n++
    makeI().n += 2
    println(v)
    println(I.inside())
}
