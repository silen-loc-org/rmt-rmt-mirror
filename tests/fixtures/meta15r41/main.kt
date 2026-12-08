class Holder<T : CharSequence>(val t: T) {
    fun size(): Int = t.length
}

class Duo<A : Comparable<A>, B : Any>(val a: A, val b: B) {
    fun bigger(other: A): Boolean = a > other
}

class Maybe<T : CharSequence?>(val t: T) {
    fun text(): String = t.toString()
}

interface Matcher<R, F>

class Router<R, F, Self : Matcher<R, F>>(val self: Self)

class Lensy<in IN : Any, out FINAL>(val get: (IN) -> FINAL)

class Tagged<T : Enum<T>>(val tag: String)

class Multi<T>(val t: T) where T : CharSequence, T : Comparable<T>

fun main() {
    println(Holder("abc").size())
    println(Duo("a", 1).bigger("b"))
    println(Maybe<String?>(null).text())
    println(Tagged<DeprecationLevel>("x").tag)
    println(Multi("m").t)
}
