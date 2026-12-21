// A receiver that kotlinc knows not to be null has no null test (row 15r44a2a1): a `val` built by a constructor
// call, and a receiver that a `!= null` check made not null. Not lowered yet.
class C {
    var n = 1
}

fun localInc() {
    val c: C? = C()
    c?.n++
    println(c?.n)
}

fun checked(c: C?) {
    if (c != null) c?.n++
}

fun main() {
    localInc()
    checked(C())
    checked(null)
}
