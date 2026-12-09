interface Factory<T> {
    fun create(): T
}

class Foo(val id: Int)

class Maker {
    companion object : Factory<Foo> {
        var count = 0
        override fun create(): Foo {
            count++
            return Foo(count)
        }
    }
}

fun main() {
    println(Maker.create().id)
    println(Maker.count)
    Maker.count += 5
    println(Maker.create().id)
    val f: Factory<Foo> = Maker
    println(f.create().id)
}
