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

// Interface supertype, member the class inherits (not overridden).
fun p(): String {
    val duck = Duck()
    if (duck is Walker) return duck.move()
    return "no"
}

// Class supertype, member overridden by Cat.
fun q(): String {
    val cat = Cat()
    if (cat is Animal) return cat.name()
    return "no"
}

// Class supertype, member only inherited.
fun r(): Int {
    val cat = Cat()
    if (cat is Animal) return cat.legs()
    return 0
}

// Class supertype, property read.
fun s(): Int {
    val box = Box(3)
    if (box is Any) return box.size
    return 0
}

// Interface supertype, member overridden by Dog.
fun t(): String {
    val dog = Dog()
    if (dog is Walker) return dog.move()
    return "no"
}

// Smart cast to a subtype: must keep the subtype and checkcast.
fun u(a: Animal): String {
    if (a is Cat) return a.name()
    return "no"
}

// Parameter receiver, supertype smart cast.
fun v(duck: Duck): String {
    if (duck is Walker) return duck.move()
    return "no"
}

fun main() {
    println(p())
    println(q())
    println(r())
    println(s())
    println(t())
    println(u(Cat()))
    println(v(Duck()))
}
