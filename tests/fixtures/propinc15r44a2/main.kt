// Increments of a property whose receiver needs a temporary (a call, a property read), or is an outer `this`:
// the receiver is evaluated once into a temporary (`astore`), or read again through `this$0` for the outer one.
class C {
    var n = 1
}

class H {
    var c = C()
}

fun make(): C = C()

class Outer {
    var n = 1

    inner class In {
        fun bump() {
            n++
            println(++n)
        }
    }

    fun run2() {
        In().bump()
        println(n)
    }
}

class L {
    var m = 2L
}

fun longCall() {
    make().n++
    println(make().n++)
    val h = H()
    h.c.n++
    println(++h.c.n)
    println(h.c.n--)
}

fun longCallLong() {
    val l = L()
    l.m++
    println(l.m)
}

fun C.bump() {
    n++
    println(++this.n)
}

fun main() {
    longCall()
    Outer().run2()
    longCallLong()
    val c = C()
    c.bump()
    c.apply { n += 5 }
    println(c.n)
}
