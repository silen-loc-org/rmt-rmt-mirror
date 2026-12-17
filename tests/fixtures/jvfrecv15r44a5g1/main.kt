fun make(): C.Companion = C.Companion

class C {
    companion object {
        @JvmField
        var raw = 1
        fun f(): Int {
            make().raw++
            val v = make().raw++
            make().raw += 2
            return ++make().raw + v
        }
    }
    fun own(): Int {
        make().raw += 2
        make().raw = 3
        return raw
    }
}

class Other {
    fun go() {
        make().raw = 7
        make().raw -= 1
        make().raw += 2
        println(C.raw)
    }
}

fun main() {
    println(C.f())
    println(C().own())
    Other().go()
}
