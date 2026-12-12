// Row 15u41i6: a smart cast of a source class value to one of its supertypes needs no checkcast.
interface Walker {
    fun move(): String = "walk"
}

interface Swimmer {
    fun swim(): String = "swim"
}

class Duck : Walker, Swimmer

fun e(duck: Duck): Boolean = duck is Walker && duck is Swimmer

fun k(): Boolean {
    val duck = Duck()
    return duck is Walker && duck is Swimmer
}

fun p(): String {
    val duck = Duck()
    if (duck is Walker) return "yes"
    return "no"
}

fun main() {
    val duck = Duck()
    println(e(duck))
    println(k())
    println(p())
    println(duck is Walker && duck is Swimmer)
}
