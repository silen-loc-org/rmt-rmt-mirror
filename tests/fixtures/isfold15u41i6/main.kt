interface Walker {
    fun move(): String = "walk"
}

interface Swimmer {
    fun swim(): String = "swim"
}

class Duck : Walker, Swimmer

fun a(duck: Duck): Boolean = duck is Walker

fun b(duck: Duck): Boolean = !(duck is Walker)

fun c(duck: Duck): Boolean = duck !is Walker

fun d(duck: Duck): String {
    if (duck is Walker) return "yes"
    return "no"
}

fun e(duck: Duck): Boolean = duck is Walker && duck is Swimmer

fun f(duck: Duck?): Boolean = duck is Walker

fun g(duck: Duck): String = when (duck) {
    is Walker -> "w"
    else -> "x"
}

fun h(duck: Duck): Boolean {
    val v = duck is Walker
    return v
}

fun k(): Boolean {
    val duck = Duck()
    return duck is Walker && duck is Swimmer
}

fun m(): Boolean {
    val duck = Duck()
    return duck is Walker
}

fun n(): Boolean {
    val duck = Duck()
    return !(duck is Walker)
}

fun p(): String {
    val duck = Duck()
    if (duck is Walker) return "yes"
    return "no"
}

fun main() {
    val duck = Duck()
    println(a(duck))
    println(b(duck))
    println(c(duck))
    println(d(duck))
    println(e(duck))
    println(f(null))
    println(g(duck))
    println(h(duck))
    println(duck is Walker && duck is Swimmer)
    println(k())
    println(m())
    println(n())
    println(p())
}
