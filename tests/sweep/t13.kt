class Stack<T> { private val items = ArrayList<T>(); fun push(x: T) { items.add(x) }; fun pop(): T = items.removeAt(items.size - 1); val size get() = items.size }
fun main() { val s = Stack<Int>(); s.push(1); s.push(2); println(s.pop() + 10); println(s.size) }
