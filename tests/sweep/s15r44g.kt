// Row 15r44g family (shared `Ref` cells of every kind, increments of them, property increments on temporary
// receivers, inline lambdas that increment a captured var, and a top-level `var` read through its accessors).
class C {
    var n = 1
}

class H {
    var c = C()
}

class L {
    var m = 2L
}

fun make(): C = C()

var top = 4

fun shared() {
    var l = 1L
    var b = true
    var d = 1.5
    var f = 1.5f
    var c = 'a'
    var s: Short = 1
    var by: Byte = 1
    var n: Int? = 1
    val g = { l = l + 2L; b = !b; d = d + 2.0; f = f + 2.0f; c = c + 1; s = 3; by = 4; n = 7 }
    g()
    println(l)
    println(b)
    println(d)
    println(f)
    println(c)
    println(s)
    println(by)
    println(n)
}

fun sharedInc() {
    var c = 1
    var l = 1L
    var ch = 'a'
    var d = 1.5
    val g = { println(c); println(l); println(ch); println(d) }
    ++c
    println(c++)
    println(++c)
    val y = ++c
    l++
    println(l++)
    println(++l)
    ch++
    println(ch++)
    println(++ch)
    d++
    println(d--)
    --d
    g()
    println(y)
}

fun receivers() {
    make().n++
    println(make().n++)
    val h = H()
    h.c.n++
    println(++h.c.n)
    println(h.c.n--)
    val lw = L()
    lw.m++
    println(lw.m)
}

fun inlineInc() {
    var x = 1L
    run { x++; x++ }
    println(x)
    var y = 1.5f
    run { y++ }
    println(y)
    var z = 0
    run { z = 3; z++ }
    println(z)
}

fun main() {
    shared()
    sharedInc()
    receivers()
    inlineInc()
    top++
    println(++top)
    println(top)
}
