class Box2<T>(val v: T)

class Holder {
    val b: Box2<String> = Box2("a")
}

fun main(args: Array<String>) {
    println(Holder().b.v)
}
