class B1 {
    var x: Int = 2
        internal set

    fun inside() {
        x = 3
        println(x)
    }
}

open class Base {
    var ins: Int = 2
        internal set

    companion object {
        var cs: Int = 4
            internal set
    }
}

class Sub : Base() {
    fun go() {
        ins = 7
    }
}

class K {
    var a: Int = 1
        internal set(v) { field = v * 2 }

    fun touch() {
        a = 5
    }
}

var t: Int = 1
    internal set

internal var u: Int = 5

fun main() {
    val b = B1()
    b.x = 4
    b.inside()
    val s = Sub()
    s.ins = 9
    s.go()
    Base.cs = 3
    val k = K()
    k.a = 6
    k.touch()
    t = 8
    u = 6
    println(b.x)
    println(s.ins)
    println(Base.cs)
    println(k.a)
    println(t)
    println(u)
}
