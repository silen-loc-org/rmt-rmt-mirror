// Row 15u41i7: a member call on a smart cast to a supertype is made on the value's own class.
interface Walker {
    fun move(): String = "walk"
}

interface Swimmer {
    fun swim(): String = "swim"
}

open class Animal {
    open fun name(): String = "animal"
    fun legs(): Int = 4
}

class Duck : Walker, Swimmer

class Cat : Animal() {
    override fun name(): String = "cat"
}

class Dog : Animal(), Walker {
    override fun move(): String = "dog walks"
}

class Box(val size: Int)

fun p(): String {
    val duck = Duck()
    if (duck is Walker) return duck.move()
    return "no"
}

fun q(): String {
    val cat = Cat()
    if (cat is Animal) return cat.name()
    return "no"
}

fun r(): Int {
    val cat = Cat()
    if (cat is Animal) return cat.legs()
    return 0
}

fun t(): String {
    val dog = Dog()
    if (dog is Walker) return dog.move()
    return "no"
}

fun u(a: Animal): String {
    if (a is Cat) return a.name()
    return "no"
}

fun v(duck: Duck): String {
    if (duck is Walker) return duck.move()
    return "no"
}

fun w(duck: Duck): String = if (duck is Walker && duck is Swimmer) duck.move() + duck.swim() else "no"

fun x(): Int {
    val box = Box(3)
    if (box is Any) return box.size
    return 0
}

fun main() {
    println(p())
    println(q())
    println(r())
    println(t())
    println(u(Cat()))
    println(v(Duck()))
    println(w(Duck()))
    println(x())
}
