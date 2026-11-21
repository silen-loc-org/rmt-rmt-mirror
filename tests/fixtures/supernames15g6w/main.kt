class Uri(val s: String) {
    companion object {
        fun of(s: String): Uri = Uri(s)
    }
}

open class Base(val f: (String) -> Uri, val n: Int)

class Child(x: Int) : Base(Uri::of, x)

fun main() {
    println(Child(1).n)
    println(Child(2).f("a").s)
}
