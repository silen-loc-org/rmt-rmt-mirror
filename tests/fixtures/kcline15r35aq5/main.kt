fun a(): Any { return String::class }
fun b(): Any = String::class
fun c(): Any { val k = String::class; return k }
fun d(): Any { return String::class.java }

class C {
    fun e(): Any { return this::class }
}

fun main() {
    println(a())
    println(b())
    println(c())
    println(d())
    println(C().e())
}
