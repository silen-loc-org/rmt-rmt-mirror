class Foo {
    fun bar(x: String): String = "a$x"
}

fun mix(f: Foo): Any {
    val b = f::bar
    return b
}

fun mix2(f: Foo): Any {
    val c = f::bar
    val d = Foo::bar
    return c
}

fun main() {
    println(mix(Foo()))
    println(mix2(Foo()))
}
