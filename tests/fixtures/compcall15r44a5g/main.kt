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

fun main() {
    println(C().direct())
    println(C.inside())
    println(make().n--)
    println(make().raw--)
    println(++make().raw)
    println(H().bump())
    make().n += 3
    println(C.n)
}
