class Stack<T> { private val items = ArrayList<T>(); fun push(x: T) { items.add(x) }; fun pop(): T = items.removeAt(items.size - 1); val empty get() = items.isEmpty() }
fun main() { val s = Stack<String>(); s.push("a"); s.push("b"); println(s.pop()); println(s.empty); println(s.pop()); println(s.empty) }
