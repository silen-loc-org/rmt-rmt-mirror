class Stack<T> { private val items = ArrayList<T>(); fun push(x: T) { items.add(x) }; fun pop(): T = items.removeAt(items.size - 1); val empty get() = items.isEmpty() }
class Bag<T> { private val items = ArrayList<T>(); fun push(x: T) { items.add(x) }; fun pop(): T = items.removeAt(items.size - 1); val size get() = items.size }
class Cell(val v: Int) { val tag get() = "c$v"; fun show() = v; constructor() : this(0) }
fun main() { val s = Stack<String>(); s.push("a"); s.push("b"); println(s.pop()); println(s.empty); println(s.pop()); println(s.empty); val b = Bag<Int>(); b.push(1); b.push(2); println(b.pop() + 10); println(b.size); val c = Cell(); println(c.tag); println(c.show()) }
