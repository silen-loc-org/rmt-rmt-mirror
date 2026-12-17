fun make(): C.Companion = C.Companion
fun makeD(): D.Companion = D.Companion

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
}
