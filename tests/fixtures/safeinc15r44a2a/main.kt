// Increment and decrement of a property through a safe call on a nullable receiver (row 15r44a2a): a statement,
// a value, a prefix, a Long, a branch, a while body, a property receiver and a call receiver.
class C {
    var n = 1
    var m = 2L
}

class H {
    var c: C? = C()
}

fun make(): C? = C()

fun inc(c: C?) {
    c?.n++
}

fun dec(c: C?) {
    c?.n--
}

fun pre(c: C?) {
    ++c?.n
}

fun postValue(c: C?): Int? {
    val v = c?.n++
    return v
}

fun preValue(c: C?): Int? {
    val v = --c?.n
    return v
}

fun printed(c: C?) {
    println(c?.n++)
    println(++c?.m)
}

fun longDec(c: C?): Long? {
    val v = c?.m--
    return v
}

fun inBranch(c: C?, flag: Boolean) {
    if (flag) c?.n++
    if (flag) c?.n-- else c?.n++
}

fun inWhile(c: C?) {
    var i = 0
    while (i < 2) {
        c?.n++
        i++
    }
}

fun viaProperty(h: H) {
    h.c?.n++
}

fun viaCall() {
    make()?.n++
}

fun viaCallValue(): Int? = make()?.n++

fun main() {
    inc(C())
    inc(null)
    dec(C())
    dec(null)
    pre(C())
    pre(null)
    println(postValue(C()))
    println(postValue(null))
    println(preValue(C()))
    printed(C())
    printed(null)
    println(longDec(C()))
    inBranch(C(), true)
    inBranch(null, false)
    inWhile(C())
    viaProperty(H())
    viaCall()
    println(viaCallValue())
}
