class G {
    var n = 0
        get() = field
    fun f(): Int {
        n++
        return n
    }
}

class G2 {
    var n = 0
        set(v) { field = v }
    fun f(): Int = ++n
}

open class O {
    open var n = 0
    fun f(): Int {
        n++
        return ++n
    }
}

class D : O() {
    override var n = 5
    fun g(): Int = n++
}

class P {
    private var n = 0
        private set(v) { field = v }
    fun f(): Int = n++
}

class PS {
    private var n = 0
        set(v) { field = v + 0 }
    fun f(): Int = ++n
}

fun main() {
    println(G().f())
    println(G2().f())
    println(O().f())
    println(D().g())
    println(P().f())
    println(PS().f())
}
